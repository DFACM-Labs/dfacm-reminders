//! A single HWND. The desktop compositor blurs only the interior of the rounded
//! rectangle. The premultiplied text and controls are a separate, sharp visual.
use crate::draw::PAD;
use windows::{
    Foundation::Numerics::{Vector2, Vector3},
    Graphics::{
        DirectX::{DirectXAlphaMode, DirectXPixelFormat},
        SizeInt32,
    },
    System::DispatcherQueueController,
    UI::Composition::{Desktop::DesktopWindowTarget, *},
    Win32::{
        Foundation::{HMODULE, HWND, POINT},
        Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dwm::*, Dxgi::IDXGISurface},
        System::WinRT::{Composition::*, *},
    },
    core::{Error, Interface, Result},
};

pub struct Runtime(Option<DispatcherQueueController>);
impl Runtime {
    pub fn start() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED)?;
            let mut runtime = Self(None);
            runtime.0 = Some(CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?);
            Ok(runtime)
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.0.take();
        unsafe {
            RoUninitialize();
        }
    }
}

pub struct Glass {
    target: DesktopWindowTarget,
    compositor: Compositor,
    background: SpriteVisual,
    ink: SpriteVisual,
    graphics: CompositionGraphicsDevice,
    context: ID3D11DeviceContext,
    surface: Option<(i32, i32, ICompositionDrawingSurfaceInterop)>,
}
impl Glass {
    pub fn new(hwnd: windows_sys::Win32::Foundation::HWND) -> Result<Self> {
        unsafe {
            let hwnd = HWND(hwnd);
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_HOSTBACKDROPBRUSH,
                (&1i32 as *const i32).cast(),
                4,
            )?;
            let compositor = Compositor::new()?;
            let interop: ICompositorInterop = compositor.cast()?;
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = device.ok_or_else(Error::from_win32)?;
            let context = context.ok_or_else(Error::from_win32)?;
            let graphics = interop.CreateGraphicsDevice(&device)?;
            let root = compositor.CreateContainerVisual()?;
            let background = compositor.CreateSpriteVisual()?;
            background.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            let ink = compositor.CreateSpriteVisual()?;
            root.Children()?.InsertAtBottom(&background)?;
            root.Children()?.InsertAtTop(&ink)?;
            let desktop: ICompositorDesktopInterop = compositor.cast()?;
            let target = desktop.CreateDesktopWindowTarget(hwnd, false)?;
            target.SetRoot(&root)?;
            Ok(Self {
                target,
                compositor,
                background,
                ink,
                graphics,
                context,
                surface: None,
            })
        }
    }
    fn resize(&mut self, w: i32, h: i32, scale: f32) -> Result<()> {
        let p = PAD as f32 * scale;
        let r = Vector2 {
            X: 25. * scale,
            Y: 25. * scale,
        };
        let size = Vector2 {
            X: w as f32 - 2. * p,
            Y: h as f32 - 2. * p,
        };
        self.background.SetSize(size)?;
        self.background.SetOffset(Vector3 { X: p, Y: p, Z: 0. })?;
        self.background.SetClip(
            &self
                .compositor
                .CreateRectangleClipWithSidesAndRadius(0., 0., size.X, size.Y, r, r, r, r)?,
        )?;
        let surface = self.graphics.CreateDrawingSurface2(
            SizeInt32 {
                Width: w,
                Height: h,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        self.ink.SetSize(Vector2 {
            X: w as f32,
            Y: h as f32,
        })?;
        self.ink
            .SetBrush(&self.compositor.CreateSurfaceBrushWithSurface(&surface)?)?;
        self.surface = Some((w, h, surface.cast()?));
        Ok(())
    }
    pub fn draw(&mut self, w: i32, h: i32, scale: f32, pixels: &[u8]) -> Result<()> {
        assert_eq!(pixels.len(), (w * h * 4) as usize);
        if !matches!(self.surface,Some((x,y,_)) if x==w&&y==h) {
            self.resize(w, h, scale)?;
        }
        let surface = &self.surface.as_ref().unwrap().2;
        // The drawing surface can be a subrectangle of a larger texture atlas.
        unsafe {
            let mut p = POINT::default();
            let dxgi: IDXGISurface = surface.BeginDraw(None, &mut p)?;
            let result = dxgi.cast::<ID3D11Texture2D>().map(|texture| {
                let area = D3D11_BOX {
                    left: p.x as u32,
                    top: p.y as u32,
                    front: 0,
                    right: (p.x + w) as u32,
                    bottom: (p.y + h) as u32,
                    back: 1,
                };
                self.context.UpdateSubresource(
                    &texture,
                    0,
                    Some(&area),
                    pixels.as_ptr().cast(),
                    w as u32 * 4,
                    0,
                );
            });
            drop(dxgi);
            surface.EndDraw()?;
            result
        }
    }
}
impl Drop for Glass {
    fn drop(&mut self) {
        let _ = self.target.Close();
    }
}

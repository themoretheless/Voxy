//! What is known of gamepads. Nobody reads a device yet: a host or a test tells what happens
//! through `InputState::on_pad`.

/// Pads that can be told apart in bindings.
pub const MAX_PADS: usize = 4;
/// Below this a stick or a trigger is at rest. The rest of the range is not stretched.
const REST: f32 = 0.15;

macro_rules! controls {
    ($($control:ident $name:literal,)*) => {
        /// A stick axis or a button. The bumper and the trigger of one side are one control.
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub enum PadControl {
            $($control,)*
        }

        impl PadControl {
            pub const ALL: &[Self] = &[$(Self::$control,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$control => $name,)*
                }
            }
        }
    };
}

controls! {
    LeftX "LX", LeftY "LY", RightX "RX", RightY "RY", DpadX "DX", DpadY "DY",
    South "South", East "East", North "North", West "West",
    LeftTrigger "LT", RightTrigger "RT", Select "Select", Start "Start",
    Up "Up", Down "Down", Left "Left", Right "Right",
    LeftStick "LS", RightStick "RS",
}

impl PadControl {
    pub fn is_axis(self) -> bool {
        (self as usize) < Self::South as usize
    }

    /// Value for the game: the right stick looks up with a negative one, like the arrow keys, and
    /// the left stick walks forward with a negative one.
    pub(crate) fn shape(self, raw: f32) -> f32 {
        if !raw.is_finite() || raw.abs() < REST {
            return 0.0;
        }
        let value = raw.clamp(-1.0, 1.0);
        if self == Self::RightY { -value } else { value }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadState {
    pub connected: bool,
    pub(crate) values: [f32; PadControl::ALL.len()],
}

impl PadState {
    pub fn value(&self, control: PadControl) -> f32 {
        self.values[control as usize]
    }
}

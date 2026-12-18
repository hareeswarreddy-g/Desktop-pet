import type { ChatterFrequency, CustomPersonalityDto, MoodId, PersonalityTraits } from "../types/companion";

export interface PersonalityPreset {
  id: string;
  name: string;
  tagline: string;
  traits: PersonalityTraits;
  custom_lines: string[];
}

export const BUILTIN_PERSONALITIES: PersonalityPreset[] = [
  {
    id: "sunny",
    name: "Sunny Can-Do",
    tagline: "Warm, encouraging, and loves getting things done.",
    traits: { playfulness: 75, chattiness: 60, curiosity: 75, energy: 80 },
    custom_lines: [
      "Can-do spirit! What are we tackling next?",
      "Small progress still counts as real momentum!",
      "Coffee break or focus sprint? Either way, I'm cheering!",
    ],
  },
  {
    id: "cozy",
    name: "Cozy Sipper",
    tagline: "Relaxed lo-fi energy with calm coffee-time vibes.",
    traits: { playfulness: 55, chattiness: 40, curiosity: 60, energy: 45 },
    custom_lines: [
      "Warm mug, steady pace, peaceful screen.",
      "Take a deep breath — your shoulders deserve a break.",
      "Sitting right here keeping your desk cozy.",
    ],
  },
  {
    id: "scholar",
    name: "Curious Scholar",
    tagline: "Observant, book-loving, and quietly focused.",
    traits: { playfulness: 45, chattiness: 50, curiosity: 95, energy: 65 },
    custom_lines: [
      "Every bug solved teaches something neat!",
      "Keeping learning mode active on your desktop.",
      "Hmm, looks like an interesting project you're building!",
    ],
  },
  {
    id: "playful",
    name: "Sparky Gremlin",
    tagline: "Bouncy, dramatic, and quick to dance or hop.",
    traits: { playfulness: 95, chattiness: 80, curiosity: 85, energy: 95 },
    custom_lines: [
      "Bet you can't catch me mid-bounce!",
      "Window edge parkour!! Look at me!",
      "Dance break? Always yes!",
    ],
  },
];

export const ALL_MOODS: Array<{ id: MoodId; label: string; color: string }> = [
  { id: "happy", label: "Happy", color: "#5EFF9D" },
  { id: "excited", label: "Excited", color: "#FFD166" },
  { id: "curious", label: "Curious", color: "#5CE1FF" },
  { id: "focused", label: "Focused", color: "#7AA2FF" },
  { id: "sleepy", label: "Sleepy", color: "#A99BFF" },
  { id: "shy", label: "Shy", color: "#FF9EBB" },
  { id: "confused", label: "Confused", color: "#FFBE76" },
  { id: "surprised", label: "Surprised", color: "#FF7B9C" },
  { id: "sad", label: "Sad", color: "#88B2E8" },
  { id: "angry", label: "Grumpy", color: "#FF6B6B" },
];

const MOOD_DIALOGUE: Record<MoodId, string[]> = {
  happy: [
    "All cozy and ready to help!",
    "Nice to hang out on your desktop!",
    "Everything feels smooth today.",
  ],
  excited: [
    "Ooh! Let's make something awesome!",
    "High energy mode unlocked!",
    "Can-do! Let's go!",
  ],
  curious: [
    "Whatcha working on over there?",
    "Ooh, what happens if we explore?",
    "Checking out the edge of your screen...",
  ],
  focused: [
    "Heads down, steady progress.",
    "Laptop out — focus sprint mode!",
    "You focus, I'll guard the desktop.",
  ],
  sleepy: [
    "Getting a little drowsy... zzz",
    "Maybe time for a quick stretch or nap?",
    "So peaceful... eyes getting heavy...",
  ],
  shy: [
    "Oh! Didn't notice you looking...",
    "Just quietly cheering from the corner...",
    "H-hi there...",
  ],
  confused: [
    "Wait... how did I end up over here?",
    "Hmm, my pixel brain is buffering...",
    "Left? Or right? Let's check again!",
  ],
  surprised: [
    "Whoa!! That was fast!",
    "Whoa — sudden takeoff!",
    "My sneakers barely kept up!",
  ],
  sad: [
    "Aww... feeling a tiny bit down.",
    "Could use a friendly wave or break.",
    "Sigh... quiet desk moments.",
  ],
  angry: [
    "Hmph! Careful tossing me around!",
    "Hey! My hair just got messed up!",
    "Okay, okay — deep breath...",
  ],
};

const FOURTH_WALL_DIALOGUE: string[] = [
  "Wait... are you actually watching me walk around your desktop wallpaper right now?",
  "Hey! Mind moving your cursor slightly to the left? It kinda tickles.",
  "I live inside a transparent Windows 11 overlay, and honestly? Pretty cozy real estate.",
  "Fun fact: whenever you toss me across the screen, my physics loop tracks pixels per second in real time.",
  "If you open Task Manager right now, I'm staying way below the 2 GB memory budget—promise!",
  "Do you ever stare at your screen and wonder if your desktop pet is judging your open tabs?",
  "Psst—anything you teach me gets quietly saved in ml_brain.json while I act like it's pure magic.",
  "Hold on... if this is a software project, tell the user I deserve extra coffee breaks.",
  "Can you see through my transparent window? Click anywhere beside me—it passes right through!",
  "Sometimes I stand right by your screen border just to pretend I'm peeking out at the real world.",
];

export function resolvePersonality(
  personalityId: string,
  customList: CustomPersonalityDto[]
): PersonalityPreset {
  const custom = customList.find((p) => p.id === personalityId);
  if (custom) {
    return custom;
  }
  return BUILTIN_PERSONALITIES.find((p) => p.id === personalityId) ?? BUILTIN_PERSONALITIES[0];
}

export function getChatterIntervalRangeSec(freq: ChatterFrequency | string): [number, number] | null {
  if (freq === "quiet") return null; // Reactive only, no unprompted autonomous speech
  if (freq === "lively") return [22, 38];
  return [46, 78];
}

export function pickDialogueLine(
  mood: MoodId | string,
  personality: PersonalityPreset,
  trigger?: "wave" | "fastDrag" | "perch" | "peerGreet" | "levelUp" | "autonomous",
  extra?: string
): string {
  if (trigger === "wave") {
    const opts = [
      "Hey there! Need a coffee break or focus buddy?",
      "Hi!! Ready when you are!",
      ...personality.custom_lines.slice(0, 1),
    ];
    return opts[Math.floor(Math.random() * opts.length)];
  }
  if (trigger === "fastDrag") {
    return Math.random() < 0.5 ? "Whoa!! Easy there, turbo pilot!" : "Weee—wait, slow down!";
  }
  if (trigger === "perch") {
    return "Ooh, comfy window edge! Great view from up here.";
  }
  if (trigger === "peerGreet") {
    return extra ? `Hey ${extra}! Good seeing you up here!` : "Hey buddy! Looking sharp!";
  }
  if (trigger === "levelUp") {
    return extra ? `Level ${extra}! New energy unlocked!` : "Leveled up!! Can-do!";
  }

  const m = (ALL_MOODS.some((x) => x.id === mood) ? mood : "happy") as MoodId;
  // Blend ~30% fourth-wall-breaking remarks into autonomous/unprompted chatter
  if (trigger === "autonomous" && Math.random() < 0.35) {
    return FOURTH_WALL_DIALOGUE[Math.floor(Math.random() * FOURTH_WALL_DIALOGUE.length)];
  }
  const pool = [...MOOD_DIALOGUE[m], ...personality.custom_lines, ...FOURTH_WALL_DIALOGUE.slice(0, 3)];
  return pool[Math.floor(Math.random() * pool.length)];
}

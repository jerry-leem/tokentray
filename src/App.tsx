import Icon from "./components/Icon";

export default function App() {
  return (
    <div className="flex h-screen flex-col items-center justify-center gap-3 bg-slate-50 text-slate-700">
      <Icon name="token" className="text-6xl text-indigo-500" filled />
      <h1 className="text-xl font-semibold">TokenTray</h1>
      <p className="text-sm text-slate-400">OpenCode usage analytics</p>
    </div>
  );
}
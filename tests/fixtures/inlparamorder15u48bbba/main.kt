// A parameter of a user inline function's lambda is listed after the lambda's own locals in the table, as its
// scope closes after theirs: `q` is listed before `it` (kotlinc's `LocalVariableTable`).
inline fun inl(f: (String) -> Unit) { f("x") }
fun String.show(p: String) = println(this + p)
fun main() { inl { val q = it; q.show("a") } }

// A local class in a lambda body, assigned to a `val`: named `MainKt$main$f$1$Lam` (the lambda's name, then
// its number), with a member function, a property read at the call site, and a second lambda that is not a class.
fun main() {
    val f = { class Lam(val n: Int) { fun twice(): Int = n * 2 }; Lam(2).twice() }
    println(f())
    val g = { 21 }
    println(g())
}

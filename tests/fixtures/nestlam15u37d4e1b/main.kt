// A local class in a lambda nested in a lambda (row 15u37d4e1b): `MainKt$main$f$1$g$1$N` (the outer lambda's
// key, then the inner one's). A class in a nested lambda's own body, a second nested lambda of the same
// name, a `run` inside a lambda and a class of the outer lambda body keep their own numbers.
fun main() {
    val f = { val g = { class N(val n: Int) { fun twice(): Int = n * 2 }; N(3).twice() }; g() }
    println(f())
    val h = { val g = { class M(val n: Int); M(5).n }; g() + 1 }
    println(h())
    val k = { class O(val n: Int); val q = { class P(val n: Int); P(2).n }; O(1).n + q() }
    println(k())
    val r = { run { class R(val n: Int); R(7).n } }
    println(r())
}

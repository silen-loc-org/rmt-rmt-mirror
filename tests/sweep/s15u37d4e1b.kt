// Local classes in lambdas nested in lambdas (row 15u37d4e1b): the inner lambda is `$1$g$1` of the outer one's key,
// with a member function, a property read, a class built and read in its own lambda, a capture of a function
// local, and an open class.
fun main() {
    val f = { val g = { class N(val n: Int) { fun twice(): Int = n * 2 }; N(3).twice() }; g() }
    println(f())
    val h = { val g = { class M(val n: Int); M(5).n }; g() + 1 }
    println(h())
    val k = { class O(val n: Int); val q = { class P(val n: Int) { fun g(): Int = n + 10 }; P(2).g() }; O(1).n + q() }
    println(k())
    val kk = 5
    val c = { val d = { class Cp(val n: Int) { fun t(): Int = n + kk }; Cp(3).t() }; d() }
    println(c())
    val e = { val d = { open class Op(val n: Int) { fun t(): Int = n * 3 }; Op(2).t() }; d() }
    println(e())
}

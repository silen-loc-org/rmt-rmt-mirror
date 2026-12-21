// Local `open` classes (row 15u37d4d1): a direct instance, a member function that a call reads, and an open
// class in a lambda body.
fun main() {
    open class O(val n: Int) { open fun f(): Int = n + 1 }
    println(O(2).f())
    val g = { open class P(val n: Int) { fun f(): Int = n * 3 }; P(2).f() }
    println(g())
    open class Q(val s: String) { open fun show(): String = "q:" + s }
    println(Q("x").show())
}

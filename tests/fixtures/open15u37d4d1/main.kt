// A local `open` class in a top-level function and in a lambda body, with an `open` member that a call reads
// (`public static` in `InnerClasses`, not `final`; the member is not `final` either).
fun main() {
    open class O(val n: Int) { open fun f(): Int = n + 1 }
    println(O(2).f())
    val g = { open class P(val n: Int) { fun f(): Int = n * 3 }; P(2).f() }
    println(g())
}

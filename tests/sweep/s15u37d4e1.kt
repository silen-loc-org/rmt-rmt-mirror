// Local classes in lambda bodies (row 15u37d4e1): a `val` lambda, an inline `run` and `forEach`, a non-inline
// lambda argument, a member function's lambda, a lambda with a function-level class and an anonymous object.
class Holder {
    fun make(): Int {
        val f = { class Q(val n: Int) { fun twice(): Int = n * 2 }; Q(4).twice() }
        return f()
    }
}

fun apply2(g: () -> Int): Int = g()

fun main() {
    val f = { class Lam(val n: Int) { fun twice(): Int = n * 2 }; Lam(2).twice() }
    println(f())
    run { class L(val n: Int) { fun next(): Int = n + 1 }; println(L(3).next()) }
    listOf(1, 2).forEach { class F(val n: Int); println(F(it).n) }
    println(apply2 { class A(val n: Int); A(4).n })
    val a = { class Lam(val n: Int) { fun v(): Int = n + 1 }; Lam(1).v() }
    val b = { class Lam(val n: Int) { fun v(): Int = n + 2 }; Lam(1).v() }
    println(a() + b())
    val t: () -> Int = { class T(val n: Int) { fun get(): Int = n * 3 }; T(2).get() }
    println(t())
    println(Holder().make())
    class Top(val n: Int)
    val g = { class G(val n: Int); G(5).n }
    println(Top(1).n + g())
    println(object { val v = 7 }.v)
    println(run { class R(val n: Int) { fun half(): Int = n / 2 }; R(9).half() })
    listOf(1, 2).forEach {
        if (it > 1) {
            class Big(val n: Int) { fun show(): Int = n * 10 }
            println(Big(it).show())
        }
    }
}

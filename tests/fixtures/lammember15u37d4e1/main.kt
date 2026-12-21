// A local class in a lambda of a member function (`Holder$make$f$1$Q`), two lambdas with a class of the same name
// (`$a$1$Lam`, `$b$1$Lam`), and a lambda with a declared type (`$t$1$T`).
class Holder {
    fun make(): Int {
        val f = { class Q(val n: Int) { fun twice(): Int = n * 2 }; Q(4).twice() }
        return f()
    }
}

fun main() {
    println(Holder().make())
    val a = { class Lam(val n: Int) { fun v(): Int = n + 1 }; Lam(1).v() }
    val b = { class Lam(val n: Int) { fun v(): Int = n + 2 }; Lam(1).v() }
    println(a() + b())
    val t: () -> Int = { class T(val n: Int) { fun get(): Int = n * 3 }; T(2).get() }
    println(t())
}

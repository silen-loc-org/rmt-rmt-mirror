enum class E(vararg val xs: Int) { A(1, 2), B(), C(3) }

enum class F(vararg val xs: Int) { A(*intArrayOf(1, 2)), B() }

enum class G(vararg val xs: Int) {
    A(1, 2, 3) { override fun f() = xs.size },
    B();

    open fun f() = xs.size + 100
}

fun main() {
    for (e in E.values()) println(e.name + " " + e.xs.size)
    println(E.A.xs[1])
    println(F.A.xs.size)
    println(G.A.f())
    println(G.B.f())
}

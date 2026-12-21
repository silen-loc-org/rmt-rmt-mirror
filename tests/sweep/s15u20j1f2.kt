enum class E(vararg val xs: Int) { A(1, 2), B(), C(3) }

enum class F(vararg xs: String) { A("a", "b"), B() }

enum class G(val n: Int, vararg val xs: Int) { A(1, 2, 3), B(4) }

enum class H(vararg val xs: Int) { A(*intArrayOf(1, 2)), B() }

enum class K(vararg val xs: Int) {
    A(1, 2, 3) { override fun f() = xs.size },
    B();

    open fun f() = xs.size + 100
}

enum class L(vararg val xs: String) {
    A("a", "bb"),
    B(),
    C("c");

    fun total() = xs.joinToString("")
}

fun main() {
    for (e in E.values()) println(e.name + " " + e.xs.size)
    println(E.A.xs[1])
    println(F.A.name + " " + F.B.name)
    println(G.A.n + G.A.xs.size + G.B.xs.size)
    println(H.A.xs.size)
    println(K.A.f())
    println(K.B.f())
    for (l in L.values()) println(l.name + " " + l.total())
}

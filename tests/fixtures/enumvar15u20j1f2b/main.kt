class Outer<U>(val u: U) {
    inner class In(val s: U)
}

enum class P(val n: Int, vararg val xs: Int) { A(1, 2, 3), B(4) }

enum class S(vararg xs: String) { A("a", "b"), B() }

enum class T(vararg val xs: String) { A("a", "bb"), B(), C("c") }

enum class V(vararg val xs: Outer<String>.In) {
    A(),
    B()
}

fun main() {
    println(P.A.n + P.A.xs.size + P.B.xs.size)
    println(S.A.name + " " + S.B.name)
    for (t in T.values()) println(t.name + " " + t.xs.size)
    println(V.B.xs.size)
}

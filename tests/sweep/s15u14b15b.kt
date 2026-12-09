enum class G(val code: Int) {
    A(1), B(2);
    val zz = 5
    var count = 0
    val label: String
        get() = "x"
    fun aa() = 6
}

enum class H(val name2: String) {
    X("p"), Y("q");
    var last = "none"
    val twice get() = name2 + name2
    fun touch(s: String) { last = s }
}

fun main() {
    println(G.A.code)
    println(G.B.zz)
    G.A.count = 4
    println(G.A.count)
    println(G.B.label)
    println(G.A.aa())
    H.X.touch("t")
    println(H.X.last)
    println(H.Y.twice)
    println(H.entries.size)
}

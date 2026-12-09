enum class G(val code: Int) {
    A(1), B(2);
    val zz = 5
    var count = 0
    val label: String
        get() = "x"
    fun aa() = 6
}

fun main() {
    println(G.A.code)
    println(G.B.zz)
    println(G.A.aa())
    println(G.B.label)
}

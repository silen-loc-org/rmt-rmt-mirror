enum class E(@JvmField var code: Int) {
    A(1), B(2);

    fun bump() {
        code++
        code = code + 2
    }
}

enum class F(@JvmField protected var code: Int, @JvmField internal var tag: String) {
    X(1, "x"), Y(2, "y");

    fun touch(): Int {
        code += 3
        tag = "t"
        return code
    }
}

fun main() {
    println(E.A.code)
    E.B.code = 3
    E.A.code++
    E.A.bump()
    println(E.B.code)
    println(F.X.touch())
    F.Y.tag = "z"
    println(F.Y.tag)
}

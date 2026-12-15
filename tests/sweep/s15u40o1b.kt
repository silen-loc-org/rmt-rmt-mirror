// An elvis on a `val` with a constant initializer (row 15u40o1b): folded, the local stored unboxed. Each form prints
// its value, so the run checks the result at run time.
fun literalInt(): Int {
    val acc: Int? = 10
    return acc ?: 0
}

fun nullInt(): Int {
    val n: Int? = null
    return n ?: 5
}

fun literalString(): String {
    val s: String? = "a"
    return s ?: "b"
}

fun elseReturn(): Int {
    val acc: Int? = 10
    return acc ?: return -1
}

fun twice(): Int {
    val acc: Int? = 10
    val a = acc ?: 0
    return a + (acc ?: 1)
}

fun main() {
    println(literalInt())
    println(nullInt())
    println(literalString())
    println(elseReturn())
    println(twice())
}

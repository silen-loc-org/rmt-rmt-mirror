// An elvis on a `val` local initialized with a constant, read directly (no lambda; row 15u40o1b): kotlinc folds the
// whole elvis, the local is stored unboxed. The `var` and the `!!` forms are the same.
fun literalInt(): Int {
    val acc: Int? = 10
    return acc ?: 0
}

fun literalString(): String {
    val s: String? = "a"
    return s ?: "b"
}

fun nullInt(): Int {
    val n: Int? = null
    return n ?: 5
}

fun variable(): Int {
    var acc: Int? = 10
    return acc ?: 0
}

fun twice(): Int {
    val acc: Int? = 10
    val a = acc ?: 0
    return a + (acc ?: 1)
}

fun elseReturn(): Int {
    val acc: Int? = 10
    return acc ?: return -1
}

fun bang(): Int {
    val acc: Int? = 10
    return acc!!
}

fun main() {
    println(literalInt())
    println(literalString())
    println(nullInt())
    println(variable())
    println(twice())
    println(elseReturn())
    println(bang())
}

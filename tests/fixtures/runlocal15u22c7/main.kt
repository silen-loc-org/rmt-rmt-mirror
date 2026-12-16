// `run` on a primitive in an argument or a `return` position (row 15u22c7: refused).
fun f(): Int {
    val x = 5
    return x.run { this + 1 }
}

fun main() {
    println(5.run { this + 1 })
    println(f())
}

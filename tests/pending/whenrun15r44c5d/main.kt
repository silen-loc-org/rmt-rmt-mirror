fun f(n: Int): Int {
    var x = 0
    when (n) { 1 -> run { x++ }; else -> run { x-- } }
    return x
}

fun main() {
    println(f(1))
    println(f(2))
}

// `println(strings(arrayOf("x", "yz")))`: the temporary of an array literal argument. Measured: byte-identical (row 15u2b).
fun strings(a: Array<String>): Int = a.size

fun main() {
    println(strings(arrayOf("x", "yz")))
}

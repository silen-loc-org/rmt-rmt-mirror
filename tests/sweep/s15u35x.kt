// Constant `toString()` of primitives and `Char` operators (row 15u35x): folded by kotlinc, run here.
fun main() {
    println(('a' + 2).toString() + ('z' - 'a'))
    println('c'.toString() + 5.toString())
    println(2.5.toString() + "!" + true.toString())
    println(("k" + 'a'.toString()).length)
    println((1L shl 3).toString() + (-7).toByte().toString())
    println(java.lang.Long.MAX_VALUE / 2)
    println((-1).toUInt())
    println(3L.toUInt())
}

// inv() of Int and Long constants and the bitwise operators of their folded results.
fun main() {
    val mask = 0xF0
    println(0xAB.inv())
    println(0xAB.inv() and 0xFF)
    println(1.inv() or 4)
    println(-1L.inv())
    println(5L.inv() and 7L)
    println(Int.MAX_VALUE.inv() xor mask)
    println(Long.MIN_VALUE.inv() shr 3)
    println(0xAB and 0xFF)
    println(0xAB or 0x100)
}

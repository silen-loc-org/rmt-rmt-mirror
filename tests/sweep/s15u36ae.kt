// Int and Long mod and floorDiv on constants (folded by kotlinc), and Math.floorMod (a Java call), with their results.
fun main() {
    println((-13).mod(4))
    println((-13).floorDiv(4))
    println((-13L).mod(4))
    println((-13).floorDiv(4L))
    println(Long.MIN_VALUE.floorDiv(-1L))
    println(Int.MIN_VALUE.mod(-1))
    println((7).floorDiv(-2) * 10 + (7).mod(-2))
    println(Math.floorMod(-13, 4))
}

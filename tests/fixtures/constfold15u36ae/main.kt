// Int and Long `mod` and `floorDiv` extensions on constants: kotlinc folds them (IntrinsicConstEvaluation,
// libraries/stdlib/src/kotlin/util/FloorDivMod.kt); Math.floorMod is a Java call and stays one.
fun main() {
    println((-13).mod(4))
    println((-13).floorDiv(4))
    println((-13L).mod(4))
    println((-13).floorDiv(4L))
    println((-13L).mod(4L))
    println((-13).mod(-4))
    println((7).floorDiv(-2))
    println(Int.MIN_VALUE.floorDiv(-1))
    println(Int.MIN_VALUE.mod(-1))
    println(Long.MIN_VALUE.floorDiv(-1L))
    println(Math.floorMod(-13, 4))
    val x = 5
    println((-13).mod(x))
    val d = 0
    println((-13).mod(d))
}

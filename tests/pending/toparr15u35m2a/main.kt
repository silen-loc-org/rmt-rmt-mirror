// Top-level properties of an `Array` type: kotlinc writes no generic `Signature` for the field or the
// getter, and the file facade's metadata names the field descriptor `[Ljava/lang/Object;` (row 15u35m2a).
private val topArr = arrayOfNulls<Any>(2)
val topNames: Array<String> = arrayOf("t")

fun main() {
    println(topArr.size)
    println(topNames[0])
}

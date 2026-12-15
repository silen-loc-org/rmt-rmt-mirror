// Row 15u45a: a line start and an inlined local's end at one offset make one label point in the nop cleanup
// (kotlinc merges the labels before it). Shapes: `IntArray.getOrElse` with an Int lambda stored to a local, and a
// `String` one.
fun main() {
    val acc = IntArray(3)
    val i = 1
    val y = acc.getOrElse(i - 1) { 1 }
    println(y)
    val s = listOf("a").getOrElse(4) { "z" }
    println(s)
}

// A `for` over an `Array<Int>` whose element is printed, followed by a statement that declares a local: kotlinc
// reads the element with `aaload; intValue`; rmt read it with `iaload`, which the verifier rejects (row 15u11b1).
fun main() {
    val arr = arrayOf(1, 2)
    for (x in arr) println(x)
    val z = "s"
    println(z)
}

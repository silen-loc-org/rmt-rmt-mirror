// `println` of a primitive `let` takes its result temporary first, then the receiver's copy (row 15u22c7ba, probe `u6`).
fun main() {
    val a = 4
    println(a.let { it + 1 })
    val s = a.run { this + 100 }
    println(s)
    println(a.let { it * 2 })
    val t = a.run { this + 2 }
    println(t)
}

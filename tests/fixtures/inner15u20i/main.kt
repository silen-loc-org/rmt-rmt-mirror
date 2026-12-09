class Outer(val base: Int) {
    inner class In(val s: String, val n: Int) {
        fun show(): String = s + n + base
    }
}

fun main() {
    val i = Outer(4).In("a", 2)
    println(i.show())
}

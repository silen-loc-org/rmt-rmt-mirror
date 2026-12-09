class Outer(val base: Int) {
    inner class In<T>(val t: T) {
        fun get(): T = t
        fun twice(): String = "" + base + get()
    }
}

fun main() {
    val o = Outer(10)
    val i = o.In<String>("x")
    println(i.get())
    println(i.twice())
}

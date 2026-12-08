class Box<T>(val item: T) {
    fun get(): T = item
}

fun main() {
    val b = Box("x")
    println(b.get())
}

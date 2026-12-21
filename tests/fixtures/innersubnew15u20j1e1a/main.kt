open class Outer<T>(val t: T) {
    open inner class In(val n: Int)
}

class Base : Outer<String>("s") {
    fun make(): In = In(3)
}

fun main() {
    println(Base().make().n)
}

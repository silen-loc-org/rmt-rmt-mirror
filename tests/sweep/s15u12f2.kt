fun f(a: Any) {
    println(a as Int)
    try {
        println(a as Long)
    } catch (e: ClassCastException) {
        println("cce")
    }
}
fun main() {
    f(3)
}

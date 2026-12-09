fun main() {
    var x: Int? = null
    x = 5
    println(x as Int)
    try {
        println(x as Long)
    } catch (e: ClassCastException) {
        println("cce")
    }
}

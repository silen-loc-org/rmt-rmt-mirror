class Measure : (String) -> Int {
    override fun invoke(text: String): Int = text.length
}

fun main() {
    val m = Measure()
    println(m("abc"))
}

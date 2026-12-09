fun asInt(s: Any): Int? = s as? Int

fun main() {
    val values: List<Any> = listOf(4, "four", 4L)
    for (v in values) {
        val t = v as? Int
        println(t)
    }
    println(asInt(9))
    println(asInt("nine"))
}

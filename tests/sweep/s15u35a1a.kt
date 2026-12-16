fun ages(): Int {
    val table: Map<String, Int> = mapOf("age" to 41, "other" to 2)
    val age: Int by table
    return age + 1
}

fun labels() {
    val title: String by mapOf("title" to "maps", "x" to "y")
    val count: Long by mapOf("count" to 9L)
    println(title)
    println(count)
}

fun main() {
    println(ages())
    labels()
    val flag: Int by mapOf("flag" to 7)
    println(flag * 2)
}

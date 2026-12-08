fun make(): LinkedHashMap<String, Int> = object : LinkedHashMap<String, Int>(16) {}

fun main() {
    println(make().size)
}

fun main() {
    val r = runCatching { 5 }
    println(r.getOrDefault(7))
}

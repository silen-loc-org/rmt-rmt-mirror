fun main() {
    val list = mutableListOf("", "a")
    list.removeIf(String::isEmpty)
    println(list)
}

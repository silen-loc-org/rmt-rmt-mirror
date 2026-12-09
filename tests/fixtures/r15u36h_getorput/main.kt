fun main() {
    val lists = HashMap<String, Int>()
    lists.getOrPut("k") { 10 }
    println(lists["k"])
}

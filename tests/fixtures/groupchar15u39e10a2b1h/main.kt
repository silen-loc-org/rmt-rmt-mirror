fun main() {
    val counts = "mississippi".groupingBy { it }.eachCount()
    println(counts)
    val text = "one two three two"
    val firsts = text.split(" ").groupingBy { it.first() }.eachCount()
    println(firsts.toSortedMap())
    val odd = "abcab".groupingBy { it.code % 2 }.eachCount()
    println(odd)
}

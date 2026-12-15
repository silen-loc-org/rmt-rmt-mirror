class Word(val s: String)

fun pairs(): Int = listOf(1 to "a").groupingBy { it.first }.eachCount().size

fun wordPairs(): Int = listOf(Word("a") to 1).groupingBy { it.first.s }.eachCount().size

fun nullable(): Int = listOf<Pair<Int, String?>>(1 to null).groupingBy { it.first }.eachCount().size

fun nested(): Int = listOf(listOf(1 to listOf("a"))).groupingBy { it.size }.eachCount().size

fun maps(): Int = listOf(mapOf(1 to 2)).groupingBy { it.size }.eachCount().size

fun sortedLists(): List<List<Int>> = listOf(listOf(1)).sortedBy { it.size }

fun main() {
    println(pairs())
    println(wordPairs())
    println(nullable())
    println(nested())
    println(maps())
    println(sortedLists())
}

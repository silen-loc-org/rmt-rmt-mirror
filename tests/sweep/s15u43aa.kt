fun main() {
    val people = listOf("a", "bb", null)
    val zips = people.mapNotNull { it?.length }
    val b: String? = System.getenv("X")
    val len = b?.let { it.length * 10 } ?: 0
    println(zips)
    println(len)
    val c = b?.let { it.length }
    println(c)
}

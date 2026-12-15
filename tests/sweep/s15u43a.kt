class Profile(val name: String?)

fun main() {
    val people = listOf(Profile("ann"), Profile(null), Profile("cy"))
    val zips = people.mapNotNull { if (it.name == null) null else it.name.length }
    println(zips)
    val name = people[2].name ?: "unknown"
    println(name)
    val len = people[0].name?.let { it.length * 10 } ?: 0
    println(len)
}

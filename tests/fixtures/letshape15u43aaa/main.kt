class Profile(val name: String?)

fun takeN(v: Int?) = println(v)

fun argShape(people: List<Profile>) {
    val zips = people.mapNotNull { if (it.name == null) null else it.name.length }
    println(zips)
    takeN(people[0].name?.let { it.length * 10 })
    val later = 7
    println(later)
}

fun retShape(people: List<Profile>): Int? {
    val zips = people.mapNotNull { if (it.name == null) null else it.name.length }
    println(zips)
    return people[0].name?.let { it.length * 10 }
}

fun stmtShape(people: List<Profile>) {
    val zips = people.mapNotNull { if (it.name == null) null else it.name.length }
    println(zips)
    people[0].name?.let { println(it.length) }
    val later = 7
    println(later)
}

fun initShape(people: List<Profile>) {
    val zips = people.mapNotNull { if (it.name == null) null else it.name.length }
    println(zips)
    val len = people[0].name?.let { it.length * 10 }
    println(len)
    val later = 7
    println(later)
}

fun localRecv(people: List<Profile>) {
    val zips = people.mapNotNull { if (it.name == null) null else it.name.length }
    println(zips)
    val n = people[0].name
    takeN(n?.let { it.length * 10 })
    val later = 7
    println(later)
}

fun paramRecv(p: Profile): Int? {
    val zips = listOf(1, 2).map { it + 1 }
    println(zips)
    takeN(p.name?.let { it.length })
    val later = 7
    println(later)
    return null
}

fun main() {
    val people = listOf(Profile("ann"), Profile(null), Profile("cy"))
    argShape(people)
    println(retShape(people))
    stmtShape(people)
    initShape(people)
    localRecv(people)
    println(paramRecv(Profile("x")))
}

class Profile(val name: String?, val address: Address?)
class Address(val city: String?, val zip: Int?)
fun main() {
    val people = listOf(Profile("ann", Address("oslo", 1001)), Profile(null, Address(null, 2002)), Profile("cy", null))
    people.map { it.name }
    val len = people[0].name?.let { it.length * 10 } ?: 0
    println(len)
}

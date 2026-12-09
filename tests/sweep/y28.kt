// Nested data classes: copy with named arguments, destructuring in loops, and equality.
data class Address(val street: String, val zip: String)
data class Contact(val email: String?, val phone: String? = null)
data class Employee(
    val id: Int,
    val name: String,
    val address: Address,
    val contact: Contact = Contact(null),
    val skills: List<String> = emptyList(),
)

fun Employee.relocate(zip: String): Employee = copy(address = address.copy(zip = zip))

fun main() {
    val base = Employee(1, "Lee", Address("Main 1", "10001"), Contact("lee@x.io"), listOf("kotlin"))
    val moved = base.relocate("94105")
    println(base.address)
    println(moved.address)
    println(base == moved)
    println(base.copy(id = 2, name = "Kim") == base)
    val (id, name, addr) = moved
    println("$id $name ${addr.zip}")
    val (street, zip) = addr
    println("$street / $zip")
    val (email, phone) = moved.contact
    println("email=$email phone=$phone")
    val staff = listOf(base, moved.copy(id = 3, name = "Ng", skills = listOf("java", "go")), Employee(4, "Oz", Address("Elm", "2")))
    for ((eid, ename, _, _, skills) in staff) {
        println("$eid $ename ${skills.joinToString()}")
    }
    println(staff.map { it.contact.email ?: "no email" })
    println(staff.filter { it.skills.isNotEmpty() }.map { it.name })
    println(staff.last().copy(contact = Contact("oz@y.io", "555")).contact)
    println(staff.groupBy { it.address.zip.length }.mapValues { it.value.size })
    println(base.hashCode() == base.copy().hashCode())
    println(base.toString().length > 20)
}

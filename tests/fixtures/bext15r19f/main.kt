class User(val name: String)

val User.upper: String
    get() = name.uppercase()

fun main() {
    val user = User("ann")
    val f = user::upper
    println(f())
    println(user.upper)
}

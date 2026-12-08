class User(val name: String)

val User.upper: String get() = name.uppercase()

val greeting: String = "hi"

fun uppers(): (User) -> String = User::upper

fun bound(user: User): () -> String = user::name

fun top(): () -> String = ::greeting

fun main() {
    println(uppers()(User("a")))
    println(bound(User("b"))())
    println(top()())
}

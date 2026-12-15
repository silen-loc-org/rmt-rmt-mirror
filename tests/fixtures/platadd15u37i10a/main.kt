class Login

fun take(s: String): Int = s.length

fun main() {
    val names = mutableListOf<String>()
    val all = mutableListOf<String>()
    names.add(Login::class.java.name)
    names.add(Login::class.java.simpleName)
    all.add(Login::class.java.name)
    val c: Class<Login> = Login::class.java
    names.add(c.name)
    names.add(c.getName())
    println(take(c.name))
    println(names)
}

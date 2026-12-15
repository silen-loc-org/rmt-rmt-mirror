class Login

fun main() {
    val list = ArrayList<String>()
    list.add(Login::class.java.name)
    list.add(Login::class.java.simpleName)
    val c: Class<Login> = Login::class.java
    list.add(c.name)
    println(list)
    val l: java.util.LinkedList<String> = java.util.LinkedList()
    l.addFirst(Login::class.java.name)
    l.addFirst(c.name)
    println(l)
}

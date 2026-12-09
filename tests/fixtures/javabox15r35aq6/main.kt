fun a() = Integer.valueOf(3)

fun main() {
    val x = Integer.valueOf(3)
    println(x)
    val l = java.lang.Long.valueOf(4L)
    println(l)
    val b = java.lang.Boolean.valueOf(true)
    println(b)
    println(Integer.valueOf(3) + 1)
    println(Integer.parseInt("3"))
    println(System.getProperty("x")?.length)
    val list = java.util.ArrayList<Int>()
    list.add(1)
    println(list)
    println(a())
}

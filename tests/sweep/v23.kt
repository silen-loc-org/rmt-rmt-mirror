class Box<T : Comparable<T>>(var v: T) { fun maxWith(o: T): T = if (v > o) v else o }
fun main() { println(Box(3).maxWith(7)); println(Box("b").maxWith("a")) }

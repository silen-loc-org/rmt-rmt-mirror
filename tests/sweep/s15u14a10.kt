fun main() { val xs = mutableListOf<Int>(); xs.add(1); xs.add(4); xs.removeAt(0); println(xs); var c = 1; val g = { c += 5 }; g(); println(c); var s = "a"; val h = { s += "b" }; h(); println(s) }
